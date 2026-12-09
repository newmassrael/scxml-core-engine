# ADR 0175 — A machine is built where it lives: its policy, its engine, a restored machine and an invoked child are written into their slot one field at a time

- Status: Proposed (2026-11-30) under the owner's standing rule (the most long-term correct, textbook structure, cost
  ignored; decided, not asked), by the session that holds ADR 0168.
- Date: 2026-11-30
- Landed: steps 2 to 4 of "Order of work" (2026-11-30). The runtime's `place` module, `Engine::new_in_place_with`
  and `new_boxed_with`, `saved_state::enter_in_place` and `PersistentPolicy::restore_in_place`; every Rust policy's
  `build_in_place` and `_in_place` constructors, `<Machine>Persist::restore_in_place` and `restore_boxed`, and a
  child started and resumed in its box; the scenario driver's rows and restorer in boxes, the session pool's
  `SessionHost::build_policy`, and D7's test (`backends/rust/scenarios/tests/`). A variable an initial value
  declared after it reads is held as a local of the constructor until the last is written, as every variable was
  before; every other is written where it lives. A generated policy now holds `unsafe` (the writes through each
  field's address), so a crate that includes a generated machine denies `unsafe_code` rather than forbidding it.
  A saved collection is read into the field that stands and judged element by element (`SavedValue::read_into`,
  `judge_saved`), so neither a restore nor a judge builds one beside it. D8 (2026-11-30): each state's entry and
  exit content and each transition's content is a function of its own (`sce_on_entry_<State>`,
  `sce_on_exit_<State>`, `sce_transition_content_<n>`), which the hooks call by number.
- Amended (2026-12-02): D9, a list a generated algorithm returns is taken into a Rust list variable with the list
  held once, in the destination the call writes, and copied into the variable where it stands.
- Amended (2026-12-09): D10, a text or a byte string stored whole into a bounded place of a Rust machine is written
  where the place stands, refused whole past the bound, so no value of the place's bound is built beside it.
- Amended (2026-12-09, amendment for C11 and C++): D11, a C11 machine writes the text a `<sce:render>` renders
  and the value a `<sce:lift>` reads into members of its scratch, so neither is a value of its bound in a frame;
  the C++ lane holds every bounded value on the heap and does not change. The four C11 sites the audit left (a
  join, a record made whole, a starting value and an event's payload) are fixed by the same rule, and what is
  left by the contract of what the machine calls is listed.
- Amends: ADR 0070 (the engine's starting values are constants written where the engine lives), whose
  `Engine::new_in_place` this completes for the policy, a restore and a child session; ADR 0045 (save and restore, a
  child resumed where it stood); ADR 0112 (the keyed session pool restores into its slots).
- Related: ADR 0086, section 16.3 (a machine generated with no deployment keeps every collection `Inline`, its
  bound reserved in the machine).

## Context

A machine generated with no deployment holds each collection at its bound inside itself (ADR 0086, section 16.3), so
a document with large bounds is a large value. `stdlib/shared/record_list.scxml` declares lists of 1024, 512 and 64
records; its policy is 410,592 bytes and its engine 411,200 (`-Zprint-type-sizes`, 2026-11-30).

Every path that builds such a machine moves it by value. `<Machine>Policy::build` binds each variable's initial value
as a local and then the struct; `new_with_session_id` wraps it in a `Result`; `Engine::new` writes it into a local
`MaybeUninit` and returns it; `saved_state::enter` takes the policy, builds an engine and returns it in a `Result`;
the generated restore writes each saved variable into the policy it was handed; a parent builds its child's policy, then
its engine, then boxes it. A debug build gives every local of a function a slot of its own, so each move is a copy of
the whole machine on the stack. Measured in the scenario table's test binary (debug, `objdump`, 2026-11-30): a row's
frame 1.23 MB, its restore closure 0.82 MB, `restore_with` 0.82 MB, `saved_state::enter` 1.24 MB, the parent's
`execute_pending_invokes` 1.23 MB and `resume_child` 2.05 MB. A step that restores needs about 4.5 MB of stack, and
the table's test thread (2 MiB) overflows. Running each row out of line (4521e1ce205) removed the sum over rows and
left this.

The engine already says what is right: `Engine::new_in_place` writes each of its fields to the slot "and keeps no copy
of the engine, in a debug build as in an optimized one". It stops at the policy, which it takes by value, and the
policy is where a datamodel's collections are. A restore and a child session have no in-place form at all.

## Decision

### D1. A policy is written into its slot

The generator gives each policy `build_in_place(slot: &mut MaybeUninit<Self>, <the parameters build takes>) -> &mut
Self`, the one body every constructor that runs at run time reaches. It writes each field of the policy through its
own address and checks, as `Engine::new_in_place` does, by a destructuring that names every field once, that no field
is left unwritten (a field added to the struct and not to the list is a compile error). The by-value constructors
(`new`, `new_with_session_id`, their `_simulated` and `_checked` twins, `for_child`) stay, each built through
`build_in_place` into a local slot, as `Engine::new` is built through `new_in_place`. `new_const` stays a constant
expression. The list of fields and their starting values is written once in the template and read by both the
constant form and the in-place form, as `engine_initial_fields!` is for the engine.

### D2. No frame holds more of a machine than one field

A debug build gives every local and every temporary of a function a slot of its own, so a body that writes forty
fields holds forty values at once. Each field is therefore written by `sce_rust_runtime::place::put(dst, make)`, out
of line, which calls `make` and writes what it returns to `dst`: the value is in that call's frame, which ends before
the next field's begins, so the most a construction holds on the stack is its largest field. A field written after
the machine stands (a restore writing each saved variable, a parent seeding its child) goes through
`place::assign(dst: &mut T, make)` for the same reason. In an optimized build both inline to the write they make.

### D3. The engine takes a policy initializer

`Engine::new_in_place_with(slot, init)`, where `init` writes the policy into the engine's own policy field
(`FnOnce(&mut MaybeUninit<P>) -> Result<&mut P, E>`), and with `alloc`, `Engine::new_boxed_with(init) -> Result<Box<Self>,
E>`, the engine built in a heap slot (`Box::new_uninit`). `new_in_place(slot, policy)` and `new(policy)` stay, through
it.

### D4. A restore is written into its slot

`saved_state::enter_in_place(slot, init, saved, clock, wall_now_ms)` builds the engine in `slot` with
`new_in_place_with` and then does what `enter` does to it. The generated `<Machine>Persist` gains
`restore_in_place(slot, init, saved, clock, wall_now_ms) -> Result<&mut Engine<P>, StateRefusal>` and, with `alloc`,
`restore_boxed`; `PersistentPolicy` the same. Each saved variable is written into the standing policy through
`place::assign`. `restore_with` and `enter` stay, through the in-place forms.

### D5. A child session is built in its box

A parent that starts or resumes a child builds the child's engine with `Engine::new_boxed_with` (a resume:
`restore_boxed`), and the initializer builds the child's policy with `for_child_in_place`, links it to the parent and
seeds it with the invoke's arguments before the engine exists, where today `child_policy` is a local. The slot the
parent keeps it in is unchanged (`Option<Box<Engine<_>>>`).

### D6. A host in this repository that keeps a machine in a heap slot builds it there

The scenario table's driver holds each row's machine as `Box<Engine<P>>` built by `new_boxed_with` and its restorer
returns one built by `restore_boxed`; the keyed session pool (`sce_rust_mesh::served`) builds and restores into its
slot the same way. A bare-metal program keeps `new_const` and `new_in_place` into a `static`.

### D7. Held by a test

A test replays every scenario of the record-list documents on a thread whose stack is smaller than the machine it
replays (`size_of::<Engine<_>>()` less one page): any step that holds a copy of the machine overflows it. It is a test
binary of its own, because an overflow aborts the process it happens in. Its machines are compiled at the debug build's
level, as a wasm32 module's are (the test profile of `sce-rust-scenarios`, and a test of the binary that refuses any
other): at the test profile's level 1 the optimiser folds away the copies this decision is about, and the test passed
while the wasm32 module overflowed its stack of one MiB on 14 of the record list's scenarios.

### D8. A dispatcher holds no content of its own

The hooks the engine calls with a number (`execute_entry_actions`, `execute_exit_actions`,
`execute_transition_content`) held every state's and every transition's executable content in one `match`. A debug
build gives every temporary of a function a slot of its own, so such a hook's frame held the temporaries of all of
them at once (measured in the scenario table's test binary, debug, 2026-11-30: 258,048 bytes for the record list's
child, 237,568 for the record list, beside 155,648 for one of its content closures, called from inside it). That is
the defect D2 removes from a constructor, one level down: the stack a step needs was the sum of every content of
the document, and not the content the step runs.

Each state's entry (its `<data>` bound late, its `<onentry>` blocks, its initial transition's content when entered
by default, its invocations deferred, what a `<final>` evaluates and raises) and its `<onexit>` blocks, and each
written transition's content, is a function of the policy of its own, out of line in a build with debug assertions
as `place::put` is: `sce_on_entry_<State>`, `sce_on_exit_<State>`, named by the state's variant, and
`sce_transition_content_<n>`, named by the transition's number in the tables. The hooks only match the number and
call it; what a hook did beside the content (publishing the configuration `In()` reads, cancelling the invocations
of an exited state) stays in the hook. Each body is rendered from the same template text as before, so its spec
citations and its order are the arm's.

The lift of a delivery's data into the typed payload (`lift_event_payload`) is a hook of the same shape, matched by
the event, and held every event's payload temporaries at once (measured in the scenario table's test binary, debug,
2026-12-02: a frame of 237,576 bytes for the record list, where its machine is about 400 KiB). Each event's payload is
made by the maker `place::try_assign` calls (2026-12-02), so the lift's frame holds none of them.

Raised events are built out of line (2026-12-02). Each `<raise>`, each `<send>` that queues its event in this
session, each `done.state` and each `error.*` the generated content raises built an `EventWithMetadata` in the
content's own frame, and that value holds the machine's whole payload sum, a list at its bound. A debug build gives
each of them a slot of its own, so content that raises many times held the sum of them (measured with gdb in D7's
test, debug, 2026-12-02: `sce_transition_content_9` of the record list, a frame of 308 KB, where its machine is about
400 KB and the thread's stack the machine less one page). The engine builds the event in a call of its own, out of
line in a build with debug assertions as `place::put` is: `EngineState::raise_event(event)`, `raise_with(event,
fill)`, whose closure writes the event's metadata (its data), `raise_external_with(event, fill)` for a send to the
session's own external queue (its send id, its origin, its data), `raise_platform_error(event, reason, detail)` and
`raise_platform_error_for_send(send_id, event, reason, detail)`; `CompiledRun` has the first two for a printed
body. Generated content calls only these, so its frame holds no event, and a test holds the Rust templates to that
(`no_rust_template_builds_the_event_it_raises`, `sce-build/src/generator.rs`).

### D9. A list a call returns is held once, in its destination (2026-12-02)

A statechart's `<assign location="x" expr="f(x, ...)"/>` takes into a list variable the list a generated algorithm
writes into a destination its caller holds (ADR 0082). The Rust statement held that list up to four times in the
frame it ran in: the destination, the block the call was as a value, the `Result` of `BoundedList::from_slice`, and
the list it unwrapped and moved into the variable. For a list at a bound of hundreds of kilobytes that is the defect
D2 removes from a constructor, in a statement.

The list is not written into the variable itself. The call may read the variable it is assigned to (`x = f(x, ...)`),
and an algorithm empties its destination before it writes (ADR 0082), so a destination that was the variable would
be emptied before the call read it; and a call that fails leaves the variable as it was, which a list written in
part would not. So the list is held once: in the destination the statement declares (`let mut sce_out = ...`), in the
closure the statement runs in, a function of its own that a build with debug assertions keeps out of line. The
statement runs the call into it and then copies it into the variable where the variable stands, with
`BoundedList::assign_from_slice`, which refuses a list past the variable's bound whole, before it writes, and the
variable is then as it was. The statement runs the statements of the call's block itself rather than taking the
block as a value (`StaticTarget::receiving_held_list` for Rust), so no temporary holds the list a second time.

A call through a statechart's adapter (an algorithm that takes or returns state) holds the algorithm's list once, in
the adapter's own frame, and answers the machine's records as a `Vec`; the variable copies from that the same way.

Held by a test: `a_rust_list_a_machine_takes_from_a_call_is_held_once_on_the_stack`
(`sce-build/tests/forge_conformance.rs`) runs the statement the lowering writes, beside the algorithm generated for
it, in a build with debug assertions. It measures the least stack the call alone into its destination returns on,
each try a process of its own since an overflow aborts the process it happens in, and holds the statement to
returning on that stack and a quarter of the list more, where the same assignment with the block written as a value
overflows it.

### D10. A text or a byte string is written where its place stands (2026-12-09)

A statechart's `<assign location="kept" expr="_event.data.user_data"/>` into a `bytes[262140]` variable was written
`self.v_kept = SceBytes::<262140, SceStorage>::from_slice(&ev.user_data)?;`: the checked constructor builds a value
of the variable's bound, its `Result` and the value it unwraps are each a temporary of that bound in the frame of
the content function, and the value is then moved into the variable. In a machine that keeps its collections in
place (`Inline`) that is a quarter of a megabyte on the stack for one statement, the defect D2 removes from a
constructor and D9 from a list a call returns, in the store of every text and byte string. A host on threads with
small stacks cannot run such a statement at all.

A Rust machine writes a text or a byte string stored whole into a bounded place where the place stands, by the
portable crate's own replacement of what the place holds: `assign_from_slice` for a byte string and `assign_str` for
a text, each of which refuses a value past the bound whole, before it writes, and leaves the place as it was, the
failure received as the constructor's was (the block ends); and, for a text the build proved to fit
(docs/adr/0133), `SceString::assign_within::<L>`, which judges the proof against the place's bound when the machine
is compiled and fails nowhere, as `within::<L>` does. No value of the place's bound is built beside it.
`StaticTarget::write_held` spells the write, `None` for every other target; `HeldValue` is the one classification of
how a store is held to its bound, which both the write in place and a target's value of the place's type
(`HeldValue::bounded`) read.

It applies to every store of a whole text or byte string into a bounded place: an `<assign>` to a variable, to a
field of a record variable, to a field of the present value of an optional record, and to the member a union's case
leaves; the variable a `<sce:call>` stores its answer in; the variable a `<sce:render>` writes; and the variable an
`idlocation` takes a generated id into. A value that reads the variable its place is in (`x = x + 'a'`,
`rec.a = rec.b`) is computed whole first, as an assignment computes it, since the place cannot be written while the
value still borrows it (`Rewrites::written_apart`). The value itself is lowered borrowed, as the constructor was
handed it, so a value a call returns is held once, in the call's destination (D9).

What is not changed: a construction still holds its largest field on the stack once (D2), so a machine whose
variable is of a quarter of a megabyte is built where a stack has room for it and run anywhere; an element appended
to a list, a value put into a map and a record made whole are built as the value they are, of the element's or the
field's bound. The C11 lane copies a text and a byte string into the buffer the place is (`memmove`), and the C++,
Go, Kotlin, Python and Swift lanes hold both on the heap, so none of them builds a value of the bound on the stack,
and none changes.

Held by tests: `a_string_written_into_a_rust_variable_is_copied_into_its_bounded_type` (the statements), the Rust
spellings of `a_statechart_takes_a_text_an_algorithm_returns`,
`an_optional_record_is_held_read_and_written_where_proven`, `a_byte_string_is_written_as_base64url_and_hex_text` and
`a_text_is_normalised_by_the_pinned_unicode_data`, the portable crate's
`a_text_proven_to_fit_is_written_where_it_stands`, and
`a_row_of_its_whole_bound_is_received_on_a_stack_of_half_the_bound` (`backends/rust/forge-conformance`), whose
machine keeps user data of 262140 bytes in a variable of that bound on a stack of 128 KiB, under a link's drive and
off it.

Alternatives rejected: boxing the value the constructor builds (the box is made of a value built first on the stack,
and allocates the bound); writing into a scratch of the place's type and swapping it in (two values of the bound,
one of them on the stack); and relying on the optimiser to fold the move away (the alternatives below refuse it for
D7, and an `Inline` statement at the debug build's level keeps it).

### D11. A C11 render's text and a lift's value are held in the machine (2026-12-09, amendment for C11 and C++)

D10 asked the same question of the Rust lane only. A C11 machine has no move to remove, but storage of automatic
duration is the same defect: a compound literal (`(char[N]){0}`), a local of a record's or a variable's type, a
struct handed or returned by value. Each store of a bounded value was audited:

| Site | C11 | C++ |
|---|---|---|
| `<assign>` of a text or a byte string | safe: `memmove` into the place, the value a pointer or a view | safe: `Bounded<std::string>`, `std::vector` on the heap |
| `<sce:call>` answer | safe: written into its member of `sm->scratch.call` (D9), copied where the variable stands | safe: heap |
| `<sce:render>` | fixed: was `(char[MAX_LEN + 1]){0}` in the content function's frame | safe: the rendering is a `std::string` |
| `idlocation` | safe: the id is written into a buffer of the machine, the local a `const char *` | safe: heap |
| `<sce:lift>` | fixed: was a local of the record's type, then `_some(local)` by value for an optional place | safe: the record's text and list fields are on the heap |
| `<send>` `<param>` | safe: written into `SCE_SCRATCH_BUF(payload)` and the pairs, values as views | safe: heap |
| `<donedata>` | safe: written into `sm->done_data` | safe: heap |
| a codec's decode | safe: a link's byte string is lent (a view into the frame, ADR 0111 D2), a text copied into the payload's buffer | safe: `std::vector`, no link coupling |

The two fixed sites. A render writes into `sm->scratch.rendered`, one buffer of the longest `MAX_LEN + 1` the
machine's renders take (`ScratchSite::Rendered`), and the variable takes the text from it in place, as an
`<assign>` does. A lift reads into `sm->scratch.lifted.of_<type>`, a member of a union of the types the machine's
lifts read (`ScratchSite::Lifted`), through a pointer, zeroed before the read; the variable takes the value from it,
and an optional place takes the value and then its flag where it stands, never `_some` of a value built beside it.
A content function never runs while another holds the scratch, so the members are shared as the call members are.

Fixed (2026-12-09), the four sites the audit left, by one rule: a value of a bound goes to the machine's scratch
or is written where its place stands, and no struct of a bound is handed or returned by value.

- The join a text concatenation writes into (`SCE_FORGE_CONCAT`) was a compound literal of the sum of the operands'
  bounds. Each statement's joins now take parts of one buffer of the scratch, `joined`, from its start, as long as
  the most any statement of the machine takes; a host's call and a seam's start share it.
- A record made whole: a compound literal of the record, `_some` and `_none` of an optional, the `_of` helpers
  that fill the buffer of a text, of a byte string or of a list and return it, and an empty list. The machine's
  target keeps each such value it spells, and its composed walks the ones they spell, by its parts; a statement
  that writes one into a place writes it where the place stands, its bytes zeroed and each part written in turn,
  an optional value's flag after its value. A value a part of which reads the place it is written to is made
  first in a member of the scratch's `made` union of its type, and the place takes it from there; so is a value
  that can fail, before the failure is read, where it was a local of its type. A list's element taken whole is
  read in the list's own place, not copied into a zero record beside it. A lift's refusal is written where the
  variable stands, not built in a local first.
- A variable's starting value: each variable the template writes starts at a whole value where it stands, at
  `_init` and where an invoked child is declared again, and a module parameter of a text or a byte string at the
  zero of its buffer.
- The `event_with_meta_t` an event is posted in carried the payload union, a schema's text fields at their
  bounds. An event handed in now carries the tag and a pointer to the payload struct, a view; the queue's entry
  holds the struct, and every lift reads into the payload the machine holds.

Fixed (2026-12-09), three of the sites that were left, by the same rule:

- A choice between two whole values (`c ? a : b`), an optional value mapped by its flag: the place takes the one
  the flag chooses where it stands, the flag read once before either value is written.
- A case of a machine's union: its constructor (`<stem>_case_<case>(T *value)`) starts the value where its place
  stands, its bytes zeroed and its tag written, and the record of a case that holds one is written into the
  case's member after it. A reader of the union reads the record into that member of the value it fills, and a
  saved union is read the same way; no record of the case is a local.
- A function of the machine that makes a value of a unit's (a list, an optional value or a union a test component
  receives) and a crossing of a union across an adapter: each is handed the place and a pointer to the value it
  maps (`void f(T *made, const U *value)`) and writes the value where the place stands, each element or case
  record written by the same rule. An adapter that answers a union writes it into the value it answers.

Fixed (2026-12-09), an algorithm's contract, by the same rule (`SCE_FORGE.md` §3.4.1 and §4.12): a C11
algorithm holds no record, union or optional record of its caller's in its frame. It is lent each it takes by a
const pointer, read through it, and handed on as the pointer it was lent; it writes a record, a union or an
optional record it returns, and any value of one that may fail, through a `T *sce_out_` its caller hands it after
the arguments. Its arguments are `(in..., [maps], out, [work], [failure])`: a list, a byte string, a text built in
a buffer and a map are written into the caller's destination as before, and declare no `sce_out_`. One that may
fail answers `bool` and records its failure in the caller's `sce_forge_algorithm_failure_t *`, last; one that
cannot answers `void` where it writes through `sce_out_`. Its `_result_t` is gone. A caller writes the value
where a statement names a place, the local it declares, the place it assigns or its own `sce_out_` where it
returns the call whole; a call made for nothing but its failure hands `NULL` for a record, a union or an optional
record, which the algorithm then writes nowhere, so no frame holds a value the caller keeps none of; and an
expression reads a narrow value of one that may fail through `<symbol>_take`,
declared after the function. A call of one that writes a wide value inside an expression, and a wide argument no
place holds, are refused by name. A statechart's adapter makes the algorithm's record where it holds it and lends
it by its address, and writes what the algorithm writes into a local of its own.

Fixed (2026-12-09), an adapter's answer, by the same rule: a statechart's adapter answers the machine as an
algorithm answers its caller. A record, an optional record or a union it answers is written into the adapter's
member of the machine's scratch (`answered`, a struct apart from the calls' union, since an expression reads the
answer after another call it makes has run), which the machine hands it after its storage as `T *out`, and the
adapter answers that address, which the machine's expression reads the value through; a narrow value it answers
itself. One that may fail is handed the statement's failure record last and hands it on to the algorithm, and
answers a zero where the call failed, which no statement writes; its `_result_t` and `_take` are gone. An
expression that calls one adapter that answers in place twice is refused by name: the second answer would be
written over the first before the expression read it.

Fixed (2026-12-09), the three sites that were left after it, by the same rule:

- The record, the optional record or the union an adapter lends the algorithm is made in its own type in the
  storage the machine holds for the call (`l<index>` of the adapter's storage), and what the algorithm writes back
  is written into that storage's `r`; neither is a local of the adapter.
- A seam's argument, a text, a byte string or a list, is filled where the machine's scratch holds the call's
  arguments, and the operation answers into the call's place in the scratch, not into a local of the start.
- A map's value a put writes, a text, a byte string or a record, is made in the scratch's `made` member of the
  map's value type, its failure read before the map is touched, and copied into the entry `_put_entry` answers;
  no local of the statement holds it and no value is handed to `_put`. A number and a value of an enum stay a
  local of the statement, as narrow as they are.

Fixed (2026-12-09), the three sites that were left by the contract of what they call, by the same rule:

- A map's key of a text, a byte string or a record is lent by `const K *` to the functions `sce/c/forge/map.h`
  declares for the map's type (its `*_WIDE_KEY_DECLARE` forms); a key of a number or an enum stays a value. The
  machine makes the key in the scratch's `made` member of its type and lends its address, and an algorithm lends
  the place that holds it.
- The crossing of a record a map holds into its unit's type and back writes through an out pointer and reads
  through a const pointer (`<record>_to_unit(U *out, const R *value)`, `<record>_of_unit(R *out, const U
  *value)`), and an expression that reads a whole record out of a map takes the same path.
- A record, an optional record or a union an algorithm returns from a local of its own body is built where its
  caller's place stands, `(*sce_out_)`, from the local's declaration on (`c11_returned_in_place`): a local of the
  returned type that a `<sce:return>` names alone, that no other return reads and that no other such local is in
  scope beside, in an algorithm that cannot fail. A body writes every wide value part by part where its place
  stands, by the path a machine's statement takes (`c11_write_whole`, `c11_put`): a record field by field, a text
  filled in its buffer, an optional value its value and its flag, and a union's case started by its constructor,
  now `void <stem>_case_<case>(T *value)` for a union's unit as for a machine's own union, the case's record then
  written into its member. No helper hands such a value back by value into a frame.

Two calls are refused by name, each of which would hand an algorithm that builds its value in place a place it
cannot write:

- `codegen/c11-unkept-value-has-no-place`: a call made for nothing but its failure hands `NULL`, and an algorithm
  that builds the local it returns where its caller's place stands, or returns whole the call of one that does,
  would have nowhere to build it.
- `codegen/c11-wide-assignment-aliases-argument`: the assignment of a wide value a call returns where an argument
  the call hands by an address into its caller's storage reads the variable assigned: a record, an optional record
  or a union lent by a const pointer, and a text, a byte string or a list handed as its view (2026-12-09), since
  the callee zeroes the place and fills it part by part while it still reads the argument. C11 refuses the aliased
  assignment of a wide value, and the other lanes take it, since they hand values by value: there the argument is
  a value of its own, and no write of the result reaches what the callee reads, where a C11 callee writes the
  caller's place while it reads the argument through a pointer into the same storage. A narrow value, and an
  argument that reads another variable, are written as before. A work area handed with each call was considered
  and refused: a call of one algorithm by another hands none.

A host that calls an algorithm is held to the same rule by the header (2026-12-09): no argument overlaps the place
`sce_out_` points to. The body writes that place part by part, its bytes zeroed first, while it still reads its
arguments, so a host that hands one struct both as an argument and as `sce_out_` (`relabel(&p, 3u, &p)`) reads a
zeroed text where every other lane reads the one it handed. The parameter is declared `T *SCE_RESTRICT sce_out_`,
which is that rule in C's own terms (what is written through the pointer is reached through no other while the call
runs), and a header that declares one states the rule in a comment above the function; GCC warns where it sees
one pointer handed twice (`-Wrestrict`). `SCE_RESTRICT` is the macro `sce/portability.h` declares, which the
header includes: `restrict` in C, `__restrict` in C++ under GCC, Clang and MSVC, and nothing elsewhere, since a C++
unit includes a generated C11 header too and C++ has no `restrict`. The const pointers an algorithm is lent stay
unqualified: two arguments may name one value, which neither writes, and that call is sound.

What is left holds a value of a bound in a frame where the value is the algorithm's own, none of its caller's, each
to be removed by its own record: a key a reader saves in a local before it walks, the `const K sce_key_` and
`const V sce_value_` an algorithm's map write holds, a record item a list's `<sce:foreach>` copies, the
`const T sce_value` a link's send holds, a wide local no return names (declared in the frame as before), the local
an algorithm that may fail returns (a call that fails leaves its caller's place as it was handed, `SCE_FORGE.md`
§3.4.1), two returned locals in scope together, and the `sce_made_` a statement declares in its block for a whole
value one part of which reads the place it writes, since a body has no scratch.

Held by tests: `c11_renders_into_a_buffer_of_the_templates_longest_text` (no compound literal of the bound, the
buffer a member of the scratch), `a_text_is_lifted_into_the_union_by_its_reader` (the lifted value a member of the
scratch, read through a pointer, the optional written in place),
`c11_a_render_and_a_lift_are_held_in_members_of_the_one_scratch` (the members), and
`c11_integration_a_render_of_a_wide_template_runs_on_a_small_stack`, whose machine renders a template of 262140
bytes into a variable of that bound on a thread of a 128 KiB stack with a guard past the bound. The four sites:
`c_joins_of_one_statement_take_parts_of_the_buffer_that_share_no_byte`,
`the_c11_machine_writes_a_join_a_seam_is_handed_into_its_buffer_for_joins`,
`a_host_actions_join_is_written_for_c_into_the_machines_buffer_for_joins` and
`c11_integration_a_join_of_wide_texts_runs_on_a_small_stack` (the join);
`c11_writes_a_whole_value_where_its_place_stands`,
`c11_makes_a_value_that_reads_its_own_place_in_the_scratch`,
`c11_makes_a_value_that_can_fail_in_the_scratch_and_starts_a_variable_in_place` and
`the_values_a_machine_s_walk_makes_whole_are_kept_by_its_target` (a record made whole and a start);
`an_event_handed_on_carries_a_view_of_its_payload_and_its_holder_the_struct` (the payload); and
`c11_integration_a_wide_value_is_written_where_it_stands`, whose machine starts a text of 262141 bytes and an
optional value of one at their literals and clears the optional value on a thread of a 128 KiB stack. The
three sites fixed after it: `c11_writes_a_whole_value_where_its_place_stands` (the choice),
`a_c11_union_case_is_started_where_its_place_stands` (the case),
`a_c11_composite_the_machine_holds_apart_is_made_by_a_function_of_the_machine`,
`a_c11_union_is_made_from_its_units_value_by_a_function_of_the_machine` and
`c11_maps_the_machines_union_into_the_units_and_back` (a value made and a crossing), and
`c11_integration_a_wide_case_and_a_choice_are_written_where_they_stand`, whose machine starts a union at a case
of a text of 262141 bytes and takes an optional text of that bound by a choice, on a thread of a 128 KiB stack.
The algorithm's contract: `a_c11_algorithm_is_lent_its_wide_values_and_writes_them_where_its_caller_holds_them`
(the signatures, the place each caller names, the `_take`, the refusals and the adapter),
`a_c11_algorithm_narrows_a_union_by_its_tag`, `an_optional_record_is_held_read_and_written_where_proven`, the
golden `tests/forge/expected/algorithm_checked_arith.c.h`, and
`c11_integration_a_wide_record_crosses_an_algorithm_on_a_small_stack`, whose algorithms take, hand on and write
back a record of a text of 262141 bytes and read a field of it on a thread of a 128 KiB stack. The adapter's answer:
`a_c11_machine_lends_an_algorithm_the_record_it_makes_and_names_the_place_it_writes` (the adapter's signature, the
place the machine hands and reads, no `_take`), `c11_maps_the_machines_union_into_the_units_and_back`,
`c11_holds_the_optional_record_of_the_scenario_machine_in_the_runtime_struct`,
`c11_an_adapters_answer_is_a_member_of_its_own_apart_from_the_calls_union`,
`a_c11_adapter_is_handed_the_failure_record_and_read_through_its_answer` and
`a_c11_adapter_answering_in_place_is_called_once_in_an_expression`. A call made for its failure alone:
`a_c11_caller_names_the_place_each_record_a_call_returns_is_written_in` and the `page_screened` calls of
`c11_integration_a_wide_record_crosses_an_algorithm_on_a_small_stack`. The three sites after it:
`a_c11_adapter_lends_a_record_from_the_calls_storage_where_it_answers_a_number` (the adapter's storage),
`a_c11_call_of_a_seam_holds_its_arguments_and_answer_in_a_member_of_its_own` and
`the_c11_machine_lends_a_byte_string_and_a_text_to_the_seam` (the seam's call),
`a_c11_map_write_puts_a_record_as_its_unit_holds_it`,
`a_c11_map_write_fills_a_text_in_the_scratch_before_the_map_takes_it` and
`c11_integration_a_wide_map_value_is_put_where_the_map_holds_it`, whose machine puts a text of 262140 bytes into
a map of texts of that bound and reads it back on a thread of a 128 KiB stack (the map's value). The three sites
fixed by the contract of what they call: `forge_map_test` (each map shape finds, replaces and removes a lent key),
`a_c11_walk_lends_a_record_item_and_key_where_the_slot_holds_them`,
`a_c11_call_lends_each_record_argument_by_an_address`,
`c11_integration_a_wide_map_key_is_lent_where_the_machine_makes_it` and
`c11_integration_a_wide_record_crosses_into_a_map_where_it_is_held` (the key and the crossing);
`a_c11_local_a_return_names_alone_is_built_where_the_callers_place_stands` and the three tests beside it in
`generator.rs`, `a_c11_algorithm_is_lent_its_wide_values_and_writes_them_where_its_caller_holds_them`,
`a_c11_algorithm_narrows_a_union_by_its_tag`, `an_optional_record_is_held_read_and_written_where_proven`,
`a_union_crosses_a_statechart_call_case_by_case` and
`c11_integration_a_wide_value_an_algorithm_returns_is_built_where_its_caller_holds_it`, whose algorithms build a
record, an optional record and a union of a text of 262141 bytes where their caller holds them on a thread of a
128 KiB stack (the returned locals);
`a_c11_call_made_for_nothing_is_refused_an_algorithm_that_builds_its_value_in_place` and
`a_c11_assignment_is_refused_a_call_whose_lent_argument_reads_the_place_assigned`, and in `expr.rs`
`a_lent_argument_that_reads_the_place_assigned_is_named`,
`a_text_handed_by_its_view_that_reads_the_place_assigned_is_named` and
`a_union_lent_by_its_address_that_reads_the_place_assigned_is_named` (the two refusals); the
`restrict` place and the rule its header states:
`a_c11_algorithm_is_lent_a_record_and_writes_the_one_it_returns_through_its_callers_place`,
`a_c11_caller_hands_on_the_pointer_it_was_lent`, `a_c11_algorithm_returns_a_union_it_was_given_or_built` and the
golden `tests/forge/expected/algorithm_checked_arith.c.h`, and
`generated_c11_algorithm_header_with_a_restricted_place_compiles_as_cxx17_and_c11` (`c11_cxx_consumption.rs`).

## Alternatives considered

- **A larger stack for the table's thread.** It would hold the copies this record removes, the bound would move with
  every document, and a parent's `resume_child` copying its child is product code that every host runs. Refused.
- **The scenario machines generated for an application processor (`Heap`).** The table replays the machines as they
  are generated with no deployment, which is the form every target holds. Refused.
- **One in-place body writing every field.** In a debug build its frame holds every field at once, the policy again
  (D2). Refused.
- **An optimized profile for the test crates.** The copies are the program's, and an optimizer that removes some of them
  is no statement that it removes all. Refused.

## Order of work

1. This record, Proposed.
2. The runtime: `place::{put, assign}`, `Engine::new_in_place_with`, `new_boxed_with`, `saved_state::enter_in_place`,
   `PersistentPolicy::restore_in_place`.
3. The Rust templates: `build_in_place` from one field list, the `Persist` forms, children built in their box,
   and each content a function the hooks call (D8).
4. The scenario driver, the session pool, and D7's test.
