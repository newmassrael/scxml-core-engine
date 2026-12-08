# ADR 0213 — A variable is held under a prefix of the variables' own on every lane, so no name a document gives is a name the generator gives

- Status: Accepted (2026-12-08), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored, decided and not asked. "Order of work" lists the steps; steps 1 to 3 land with this record.
- Requested by: a downstream consumer's claim, its item 29. A `datamodel="sce-static"` machine that declares
  `<data id="session_id" sce:type="string[36]" expr="''"/>` passes `sce-codegen check`, and the Rust machine
  generated from it does not compile: one struct declares `session_id` twice (E0124). The consumer renamed its
  variable. It asks that a name a document may use not depend on what one lane happens to generate.
- Amends: docs/SCE_ACCEPTED_SUBSET.md section 2.15 (the Rust paragraph: how a variable is held and read).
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
| Interpreter | a global of the session's script scope under the author's id (`JsTarget`) | the engine's variable read, by the id | **Shared.** Left open |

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
  variable `new`, `build` or `actions` is a function defined twice; one named as a function of the runtime's trait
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
- **D8. Nothing is refused.** No diagnostic is added and none changes. A document may name a variable anything the
  grammar of a code identifier accepts, less the reserved words of the languages that write the name in form 2
  (`validation/reserved-code-identifier`, as before; those are the language's words, not the generator's).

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

## Order of work

| Step | What | State |
|---|---|---|
| 1 | This record | Lands here |
| 2 | Rust: the member under `v_` (D2), the host's names from the id (D3), `rust_policy_methods` and `rust_policy_fields` (D4), the reader withheld (D6); the tests of D5 over every lane; the claim's document as the fixture `static_session_named` | Lands here |
| 3 | Kotlin, Swift, Python and C++: a reader spelled as a variable's member is withheld (D7); the Rust policy's fixed field `child_session_id` is removed | Lands here |
| 4 | Two ids one fold makes equal, and an id a fold empties: refused where the document is read, for every lane, which needs a diagnostic of its own | Left open |
| 5 | The Interpreter: the variables apart from the names the lowering and the language put in the script scope | Left open |
| 6 | A forge Procedure on Rust reaches its data as `self.<snake_case id>`; its names are judged by `forge/declared_names.rs`, by a list, and are a different document kind from this record's | Left open |
| 7 | The Rust `<assign>` and `<send idlocation>` arms for a machine with no script engine and no lowered statement write `self.<snake_case location>` (`actions/assign.rs.jinja2`, `actions/send.rs.jinja2`). A `sce-static` document does not reach them: each of its statements is lowered or refused. Whether any document does is not established | Left open |
| 8 | The names the other lanes build from an invoke's id (`child_<id>` and its like) against their own fixed members: read for Rust here, not for the other six | Left open |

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
  lane's own suite once its committed tree is generated again.
