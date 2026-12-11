# ADR 0206 — A bound may be a value its machine reads at open, held in storage its opener lends, and every write against it is proved, answered or refused

- Status: Proposed (2026-12-08), under the owner's standing rule (the most long-term correct structure, textbook in its
  foundations, cost ignored; decided, not asked). The main session decided its premise the same day: an instance
  count, a byte string's bound and a collection's cell count may be values read at open, the storage given by the
  caller, and nothing taken from a heap after open. This record designs that premise; each question it left is decided
  below by the textbook rule and the records it generalises.
- Date: 2026-12-08
- Requested by: a downstream consumer's census of what its hand-written logic needs (gap U16, "a queue or pool whose
  capacity is a run-time value"), at its rows S11 15 and S11 35; S12 13 (a cell whose size the C program gives and no
  build bound limits) is the same gap.
- Generalises: ADR 0154 (a map's slot count fixed when its host lends a run) to every bound a statechart variable's
  type writes, and keeps the judgement of 2026-11-20 that ADR 0108 D4 and ADR 0111 D4 state: a run-time value
  `c <= B` under a build bound `B`, the type holding `B` and the value holding `c`.
- Amends, once accepted (each amended document gains an "Amended by: ADR 0206" line in the landing that moves it):
  - ADR 0086 section 1, the grammar of a bound: `B ::= ... | @<name>` (D2);
  - ADR 0108 D4, "A limit set at run time": the limit may be written in the type as the open value it is (D2, D5);
  - ADR 0154 D1: a lent map's run may be the machine's, lent at its open, its limit the open value (D4);
  - ADR 0109 D12: `sce:from` names a third source, `open` (D1);
  - ADR 0172 D1a: `sce:range-min` and `sce:range-max` are read on an open value too (D1);
  - `docs/SCE_ACCEPTED_SUBSET.md` section 2.15 and its appendix, and `SCE_ERROR_CONTRACT.md` (D8).
- Scope: the type grammar and its judgement, the `sce-static` statechart's parser and judge, the verdict of every
  write (one judge before any lane), the Rust and C11 runtimes (a run cut into stripes, the refusal of an open) and
  every lane's generated constructor (D7).
- Related: ADR 0082 and ADR 0184 (an algorithm writes into storage its caller holds), ADR 0086 (a bound is part of a
  type), ADR 0108 D2 and D4 (a map's order; a full map answers `full`), ADR 0111 D4 (a pool's count at construction
  under its build bound), ADR 0154 D1 and D2 (a lent map; an entry stays in its slot), ADR 0166 and ADR 0192 (a bound
  as a term of an algebra of bound parameters), ADR 0175 (a machine is built where it lives), ADR 0187's amendment of
  2026-12-07 (a guard on a length proves what it bounds, by a zone), ADR 0109 D12 (a value the machine reads when it
  starts and never writes).

## Context

The consumer keeps, beside its protocol's state, stores its C ABI's caller sizes when it opens a session:

- **S11 15**: the last value of each instance, in storage the caller gives, `capacity` bytes each; a value longer than
  the room is refused and the one before is kept. The instance count and the room per instance are both values the
  caller gives at open.
- **S11 35**: live samples held back until the first replay round is over, a ring of cells in the caller's store; a
  sample that does not fit, or a full store, ends the hold; the cells are released in arrival order. The cell count
  and the cell size are both values the caller gives at open.
- **S12 13**: a stream table whose value cell's size is the C program's argument, with no build bound at all.

What SCE has, checked at `21843283940`:

- **A bound is a number of the build.** `bytes[N]`, `string[N]`, `list<T>[N]`, `map<K, V>[N]` and `set<K>[N]`
  take a number, a limit a build moves (`name=N`, ADR 0050) or a bound parameter of a generic document (`$N`,
  ADR 0166), which an import fixes. Nothing in a statechart's type names a value its machine learns at run time.
- **A limit read at run time is data the document carries beside the type** (ADR 0108 D4): a variable holds the
  configured limit, a guard compares a count with it, and the type's bound is the most any configuration allows. The
  storage of that bound is reserved in the machine on every lane with no heap (C11, Rust inline), however small the
  configuration, which is what a caller that sizes its stores by its own configuration cannot accept.
- **A map may be lent its slots** (ADR 0154): `BoundedMap::over(seed, slots)` takes a run whose length is the map's
  limit `c <= N`, and C11's `prefix##_init_over` the same. But a run is lent by the host to one map value; a
  generated machine holds its own maps and lends nothing, and no byte string or list has a lent form in a machine.
- **A pool and a queue take their count at construction** (ADR 0111 D4: `1 <= c <= B`). The pool's has landed; the
  queue's has not.
- **SCE refuses at build what can be refused at build** (`docs/SCE_ACCEPTED_SUBSET.md` section 2.15, and the judge
  of a whole list taken from a call: "a bound that could be passed is refused when the document is built and not by
  an overflow later"). A value whose bound may pass its place's is `MisfitReason::Bound`.

## The textbook structure

- **A discriminant fixes a bound when an object is made.** Ada's discriminated records (RM 3.7) let a component's
  bounds be values fixed at the object's creation and constant for its life; the constraint is checked once, where
  the object is made (RM 3.7.2), and the bounded containers take their capacity so (`Ada.Containers.Bounded_Vectors`,
  RM A.18.19, the `Capacity` discriminant). SPARK proves each operation against the discriminant as against any
  constant.
- **A nested array of run-time extents is laid out row-major from the extents.** C99's variably modified types
  (6.7.6.2) and Fortran's explicit-shape dummy arrays compute an element's place from the extents the program gives
  at run time: in an array of `n` rows of `m`, row `i` is `[i * m, (i + 1) * m)`.
- **No memory is taken after initialisation.** The Power of Ten's rule 3 and MISRA C:2012 Directive 4.12: a program
  that must not run out of memory obtains it once, from what it holds, and checks it there. ADR 0082, ADR 0111 D4 and
  ADR 0154 give SCE this shape for a list, a pool and a map; this record gives it to a machine.
- **The type holds the bound, the value the limit** (ADR 0108 D4, ADR 0111 D4): one saved state means one thing on
  every build, and storage never grows.
- **A check the build can drop is a proof.** A write whose value's bound is at most the least the open admits needs
  no check, as an index the build proves needs none (ADR 0187's amendment); one it cannot prove keeps the check the
  bound of the build already has where it is written.

## Decision

### D1. An open value: a variable the machine reads when it is opened and never writes

```xml
<data id="instances" sce:type="uint32" sce:from="open" sce:range-max="256"/>
<data id="room"      sce:type="uint32" sce:from="open" sce:range-min="1"/>
```

- **`open` is a third source of `sce:from`**, beside `deployment` (ADR 0109 D12) and `journal` (ADR 0114 D1): the
  value is given by whoever opens the machine, once, before any variable is declared, and held unchanged for the
  machine's life. The document reads it as a variable of its type in every guard and expression and in the initial
  value of every variable, and writes it nowhere.
- **Its type is an unsigned fixed-width integer of at most 32 bits** (`uint8`, `uint16`, `uint32`), since a bound
  is a 32-bit number (ADR 0086 section 1). Any other type is refused.
- **Its range is its build maximum.** `sce:range-min` and `sce:range-max` are read as ADR 0172 D1a reads an
  input's: an integer of the value's type, each end left out at the type's own, the most at least the least. The
  range's most is the value's **build maximum** `B`; an open value with no `sce:range-max` has its type's most as
  `B` (`2^32 - 1` for a `uint32`), which is an open value **without a build maximum**. The range's least is the
  value's **least** `L`, `0` where none is written: a table configured empty is admitted, as ADR 0154 admits a map
  lent no slot.
- **What it is not.** It takes no `expr`, no `<sce:set>` and no in-line content, since the document gives it no
  value; no `sce:direction`, since it is neither published nor sampled each turn; and it is declared in the
  document's top-level `<datamodel>`, never a state's, since a machine is opened once. A test component, which the
  test system starts with the suite's module parameters, declares none. Each is `scxml/static-datamodel-rule`.
- **A write of it is refused** at the element, as ADR 0109 D12 refuses a write of a deployment value: every statement
  that writes a value the deployment supplies, naming an open value or a place inside it, is
  `validation/open-value-assigned`.
- **A child is opened by its host.** A statechart that declares an open value is opened by a host that lends it
  storage (D3); a parent's `<invoke>` holds no storage to lend and is refused at the invoke
  (`scxml/static-datamodel-rule`; Not in scope).
- **It is part of the machine's interface, not of its state.** The manifest lists each open value with its type and
  range (`open_values`); no saved state holds it, and it is no line of the saved-state shape, as a deployment value
  is none (ADR 0109, Open question 3).

### D2. A bound may name an open value: `[@name]`

```xml
<data id="last" sce:type="map&lt;uint32, bytes[@room]&gt;[@instances]"/>
```

- **The grammar** gains one form of the bound: `B ::= ... | @<name>`. The name is an open value's id. The sigil
  keeps the open value apart from a bound parameter (`$N`, fixed by an import, at build) and from a limit name
  (`name=N`, fixed by a build), so the time each is fixed is visible where it is used. An open bound is one name alone: no expression of open values and no mix with `$` (Not in scope).
- **It stands in a statechart's own variable**, top-level or a state's, at any depth of its type: the bound of a
  text, a byte string, a list, a map or a set. It stands nowhere else: an event schema's field, a codec's entry, an
  algorithm's parameter, local or return, a deployment value, an input, an open value's own type and a
  `<param>`'s are interfaces whose bound fixes a largest encoding at build (ADR 0086 section 2), and an open bound
  there, or one that names no open value of the document, is `validation/open-bound-misplaced`.
- **A type's build bound is the open value's build maximum.** Every size the build computes of the type (its largest
  encoding, its saved form's bound, its JSON schema, the snapshot) is computed at `B`, so one saved state means one
  thing on every build and, since `c <= B`, on every open. A variable's type states no lower count (ADR 0086
  section 15.7), so none stands beside an open bound.
- **Within the type algebra** an open bound is a third kind of term beside a number and a bound parameter
  (`Bound::open`): it is equal only to itself, and a value of a number bound `b` fits a place of the open bound
  `@n` where `b <= L` (D5 item 1).

### D3. The open: the values and the storage, given once and checked once

A machine that declares an open value is built by one constructor, `open`, which takes the values and, on the lanes
with no heap, the runs that hold its variables. It replaces, for that machine, every constructor that takes neither.

- **The values.** Each lane generates one record of them, a field per open value in declaration order, of its type:
  Rust `<Machine>Open`, C11 `<machine>_open_t`, C++ `<Machine>Open`, Kotlin, Go, Python and Swift a class or
  struct of the same name, the Interpreter the session's start arguments of the same names.
- **The runs** (Rust and C11, D4). Rust: `<Machine>Lent<'a>`, one `&'a mut [T]` per run, `T` the run's element type,
  and `<Machine>Open::needs(&self) -> Result<<Machine>Needs, OpenRefused>`, the length each run must have; the policy
  gains `open(<the parameters build takes>, open: <Machine>Open, lent: <Machine>Lent<'a>) -> Result<Self,
  OpenRefused>` and `open_in_place(slot, ...)` (ADR 0175 D1), and its type carries `'a`, so the compiler refuses any
  use of the machine past the storage. C11: `<machine>_lent_t`, a pointer and a count per run;
  `<machine>_needs(const <machine>_open_t *, <machine>_needs_t *)`; and `<machine>_open(<machine>_t *sm, const
  <machine>_open_t *values, const <machine>_lent_t *lent, sce_open_refusal_t *why)`, which takes the place of
  `<machine>_init` and returns `sce_open_status_t`. Where every open value of a variable has a build maximum, C11 also
  defines `<MACHINE>_<VARIABLE>_<RUN>_MAX`, the run's length at the maxima, so a program that sizes its stores
  statically declares them at that length.
- **The check, once.** The open checks each value against its range (`OutOfRange`, naming the value, what was given
  and the range), computes each run's length in checked arithmetic (`Overflow`, naming the run), and checks each run
  lent at least that long (`Short`, naming the run, its need and its length); a longer run is used to its need, as
  ADR 0154's cells are. `OpenRefused` is one type of the Rust runtime and `sce_open_status_t` with
  `sce_open_refusal_t` one of the C11 runtime, which every machine names. A refused open leaves no machine (Rust)
  or a machine in no configuration that every call refuses (C11, as an `_init` that failed). After the open, no
  write checks storage: each checks only what D5 gives it.
- **No heap after open.** On Rust (a machine opened over lent runs) and C11 nothing is allocated or reserved once
  the open returns; every run is the opener's. A machine with an open value has no `new_const`: its storage exists
  only at its open.
- **The heap lanes** (C++, Kotlin, Go, Python, Swift and the Interpreter) take the values and check their ranges, and
  no run: they hold a variable's storage as ADR 0108 D4 "Storage" gives it, grown as it fills, to at most the open
  value. A document sees the same answers at the same writes on every lane (D5); the storage discipline is the
  bounded lanes' contract, and the managed lanes, which allocate a value whenever they build one, cannot keep it.

### D4. The storage: a run per open bound, cut into stripes by the slots that hold it

- **Each open bound of a variable's type is one run.** The outermost one holds its collection's slots: a map's
  slots, as `LentSlot` or `LentIndexedSlot` with its index's cells as ADR 0154 D1 gives them; a list's elements; or a
  byte string's or a text's bytes. A bound inside it (the value at a key, an element) is a run of its open value
  times the slot count of every collection that encloses it: in `map<uint32, bytes[@room]>[@instances]`, the value
  held in the map's slot `s` is the stripe `[s * room, (s + 1) * room)` of a run of `instances * room` bytes, and
  its length is kept in the slot. That is the row-major layout of an array of run-time extents.
- **A stripe never moves.** An entry stays in its slot from the put that inserts it to the remove that takes it out
  (ADR 0154 D2), and a list's element keeps its index, so the stripe a slot names is the entry's while the entry is
  held, and a put that replaces a value writes its stripe in place.
- **A bound of the build inside an open collection stays in the slot**, inline as today (`map<uint32,
  bytes[64]>[@n]` lends one run of slots, each holding its 64 bytes); **an open bound inside a collection of the
  build** is a run of its stripes beside the collection's own storage (`map<uint32, bytes[@room]>[16]` lends one run
  of `16 * room` bytes).
- **The map's storage is the lent twin of the one its deployment names** (ADR 0086 section 16): `Linear` lends
  `Lent`, and `Inline`, the class's default, lends `LentIndexed`. The map's limit is the run's length, which the
  open made the open value.
- **One runtime type each.** Rust `sce_portable_bytes::Stripes<'a, T>` (a run of `T` cut into stripes of a length
  given at its making, indexed by the slot's number, the stripe's held length beside it in the slot), and C11
  `sce_stripes_t` in `sce/stripes.h` of the C runtime; the generator names them and writes no layout of its own.

### D5. Every write against an open bound is proved, checked, answered or refused

The verdict of each write is computed once, before any lane renders, by the one judge of the statechart, so every
lane agrees by construction; no lane emits a check for a write D5 proves, and every lane emits the one D5 checks.

1. **A whole value written into a place of open bound `@n`** (an `<assign>`, the value of an `<sce:put>`, a write
   through a nested place, the place an `<sce:lift>` or a call's `location` writes) is **proved** where:
   - (a) the value's bound is `@n` itself; or
   - (b) the value's bound is a number `b`, or another open value whose build maximum is `b`, and `b <= L`, the
     least of `n`.

   A text or a byte string not proved is **checked where it is written**, as a text and a byte string are held to a
   bound of the build today (`docs/SCE_ACCEPTED_SUBSET.md` section 2.15, "A byte string"): past the open value
   nothing is written, `error.execution` is raised and the block ends, so a put whose value is too long leaves the
   map as it was. A list, a map or a set not proved is **refused at build**, `validation/open-bound-unproved`, as one
   whose bound may pass a build bound is refused today ("a bound that could be passed is refused when the document is
   built and not by an overflow later"), naming the place, the value's bound and the open value's least. A proved
   write emits no check. S11 15's "a value longer than the room is refused and the one before kept" is the checked
   put, or the document's own branch `<transition cond="len(_event.data.value) <= room">` where it counts the refusal;
   the check stays under the guard, one comparison.
2. **A write that grows a count** answers at run time, as it does at a build bound: an `<sce:append>` to a list of
   open count `c` holding `c` elements raises `error.execution` and ends the block, as an append to a full list
   does; an `<sce:put>` of an absent key to a map or a set holding `c` entries answers `full`, or with no
   `outcome` raises `error.execution` (ADR 0108 D4). Here `full` means both of what ADR 0108 D4 and ADR 0154 D1
   kept apart: the limit and the storage are one value.
3. **A write that shrinks** (`<sce:remove>`, `<sce:clear>`) never fails.
4. **A value of an open bound read into a place of the build** (a `<send>`'s `<param>` and `namelist`, a
   `<donedata>`, an algorithm's argument whose slot states its bound) is judged at its build maximum, as any bound is:
   it fits where `B` fits. An open value without a build maximum fits no stated bound; the refusal is
   `MisfitReason::Bound` as today.
5. **An algorithm** takes an open-bounded value by value at its build maximum (an instance of `[$N]` at `B`, ADR
   0166 D5). An `inout` map of open count is a lent map, whose puts answer `full` at its limit (ADR 0154 D1), and
   is lent as any map is. An `inout` list, text or byte string of open bound, and a map whose value holds an open
   bound, are refused at the call, `validation/open-bound-misplaced`: the algorithm's writes into it were proved at
   its instance's bound and not at the open value (Not in scope). A return written into a place of open bound is
   item 1 with the return's bound.
6. **An initial value** of a place of open bound is proved by item 1 (a) or (b), or refused at build: a text's or a
   byte string's literal longer than the open value's least is refused as one longer than a bound of the build is,
   since no guard runs before a variable starts and an open must not fail on the document's own literal.
7. **A restore** writes a saved state into a machine opened with its own values, and checks each held value against
   them: a count at most its open value, a length at most its own. A value past them refuses the restore, which
   leaves the machine as it was opened (Rust `StateRefusal::PastOpen`, C11 `SCE_RESTORE_PAST_OPEN`, and the
   restore's refusal on each heap lane). The check belongs to the restore, which checks a saved state's shape
   already.

### D6. Saved state, the manifest and the formal model

- **The saved form is unchanged**: a value is written as its type's, its bound at the build maximum. An open value is
  not saved (D1).
- **The manifest** lists `open_values`, each with its type and range, beside `host_inputs`.
- **The formal model** reads an open value as a constant over its range (a TLA+ `CONSTANT` with the range as an
  `ASSUME`), so a property proved holds at every open the range admits.

### D7. Lanes

All eight lanes hold the types an open bound reaches. Rust and C11 take the runs (D3, D4); C++, Kotlin, Go, Python,
Swift and the Interpreter take the values. The lanes that serve an open value are one table,
`OPEN_VALUE_BACKENDS`, as `DECIMAL_BACKENDS` is one: a lane joins it in the step that lands its constructor and its
storage, and until then refuses a document that declares an open value by name (`generate/unsupported-feature`),
naming the place and the lanes that serve it, before it renders a line of it.

### D8. Diagnostics

Three codes, each with its row in `SCE_ERROR_CONTRACT.md` and the acceptance appendix:

| Code | Stage | Where |
|---|---|---|
| `validation/open-value-assigned` | validation | D1: a statement writes an open value or a place inside it |
| `validation/open-bound-misplaced` | validation | D2 and D5 item 5: an open bound where none stands, or one naming no open value |
| `validation/open-bound-unproved` | validation | D5 item 1: a whole list, map or set written into a place of open bound that no rule proves fits |

The declaration's own rules (D1: its type, its range, its place, its attributes) are `scxml/static-datamodel-rule`,
as a deployment value's are.

## Not in scope

- An expression of open values in a bound (`[2 * @room]`), or one mixing an open value with a bound parameter.
- An open bound in a wire type (an event's field, a codec), and in a kind's element: a `queue`'s and a
  `buffer-pool`'s count at construction is ADR 0111 D4's, and their element is a schema's record.
- A child statechart opened by its parent with storage the parent lends.
- A run lent again, or a machine opened again with other values: a new open is a new machine.
- A guard that removes the run-time answer of item 2: a count that reaches its open value is answered, not proved.

## Consequences

- S11 15 is `map<uint32, bytes[@room]>[@instances]`, written by a put under a guard on the value's length; S11 35 is
  `map<uint32, bytes[@cell]>[@cells]` keyed by arrival, whose put answers `full` when the store is full and whose
  walk, in the order the keys were put (ADR 0108 D2), releases the samples in arrival order; S12 13's cell is
  `bytes[@cell]` of an open value with no build maximum. A C caller lends exactly the cells its configuration gives,
  and a configuration of 0 cells costs no byte.
- A machine with an open value carries a lifetime in Rust and an `_open` in place of `_init` in C11; every other
  machine is generated as before.
- A text or a byte string too long for its open room fails where it is written, as one too long for a bound of the
  build does; a whole list, map or set that may pass an open count is refused at build unless the least admits it.

## Alternatives rejected

1. **ADR 0108 D4's form alone** (a build bound in the type, the configured limit as data, a guard). The storage of
   the bound is reserved in the machine on C11 and inline Rust, which is the memory the caller sizes by its own
   configuration, and a byte string's room cannot be held as a limit beside its type at all.
2. **A build refusal of every text or byte string not proved to fit.** A text and a byte string are held to a bound
   of the build where they are written, past it `error.execution`; an open bound is a bound, and a refusal of the
   same write at an open bound would make a value from an event of a larger bound unwritable whatever the document
   guards. A list, a map and a set taken whole keep their build refusal for the same reason in reverse.
3. **An open value as a `$` parameter fixed at open.** The sigil would name two times of fixing, and an import
   substitutes every `$` it is given while it must never touch an open value.
4. **One untyped arena the machine carves.** Rust would cut typed slots out of bytes with `unsafe` casts and an
   alignment per target, and C11 would compute padding; typed runs keep each element at the type the caller's array
   declares, and the compiler checks the caller's arrays.
5. **Lent arrays on the heap lanes too.** A managed language allocates whenever it builds a value; "no heap after
   open" cannot be kept there, and the observable answers, which can, are kept on every lane.
6. **An instance count as a pool of machines.** S11 15's instances are a table's keys (ADR 0108), not sessions; a
   pool of statechart instances by key is ADR 0111's item 4c.

## Order of work

1. This record.
2. The front end: D1 (the declaration, its rules and its write's refusal), D2 (the grammar, where an open bound
   stands, the build maximum), D5's verdicts (items 1, 4, 5 and 6), `OPEN_VALUE_BACKENDS` empty so every lane refuses
   by name, D8's codes, section 2.15 and the appendix.
3. Rust: `Stripes`, `OpenRefused`, the generated `Open`, `Needs`, `Lent` and `open`, the checks D5 items 1 and 7
   emit; two conformance fixtures, S11 15's shape and S11 35's, each replayed at two opens.
4. C11: the same, with `sce/stripes.h` and the `c11-mcu` gate's lent machine.
5. The Interpreter, C++, Kotlin, Go, Python and Swift, each joining `OPEN_VALUE_BACKENDS`.
6. The consumer's rows S11 15, S11 35 and S12 13 written as documents at its pin.

## Record of step 3

Step 3 landed on Rust for one shape of an open bound, and refuses every other by name. What landed:

- **The table.** `OPEN_VALUE_BACKENDS` is `[Rust]`: every other backend, and the Interpreter's lowering, still
  refuses a document that declares an open value by name (D7).
- **The runtime.** `sce_portable_bytes::Stripes` and `StripedMap` (a `BoundedMap` of each key to its value's
  length over `LentIndexed` slots, its values in the stripes of a lent run); `open::{in_range, length, cut,
  striped_map}` and, with `std`, `open::for_life`; `OpenRefused`; the reads `portable::stripes::{value, text}`;
  and the saved state's `striped_map_to_saved`, `striped_map_read_into` and `striped_map_judge`.
- **The machine.** `<Machine>Open` (with `read`, the reader of a JSON object of the values, where the machine has
  `std`), `<Machine>Needs`, and, where the machine holds a map in stripes, `<Machine>Lent<'sce_open>` and
  `<Machine>Needs::for_life` (`std`). The policy's one constructor is `open` and `open_in_place`
  (`open_simulated` and `open_simulated_in_place` for a machine that states a duty), each taking the proven
  `SessionId`, the parameters every constructor takes, the values and the runs; a machine with an open value has no
  `new`, `new_const`, `for_child` or `Default`.
- **The scenarios.** A scenario states the values under a top-level `open`, an object of the values by id, and the
  vocabulary gains `no-open`, `open-not-read`, `unknown-open-value`, `missing-open-value` and
  `open-value-range` (`sce-build/src/scenario_replay.rs`). The Rust replay opens a row marked `% <Open>` with the
  scenario's `open` over runs made for the replay's life. `static_datamodel/static_open_frames.scxml`, a map of
  frames and a map of labels by sensor, is replayed at two opens, a restore among the steps.

Decided while landing it:

1. **One shape: a map of byte strings or texts in stripes.** A top-level variable `map<K, bytes[@m]>[@n]` or
   `map<K, string[@m]>[@n]`, its key no open bound, is the one shape of an open bound Rust holds, S11 15's. A list,
   a text or a byte string of an open bound, a map whose values are of a bound of the build, and an open bound
   inside a record are each refused by name, naming D4 and this record (`STRIPED_LANDING`); S11 35's ring of cells
   is a list of open count and lands with the list's run.
2. **What the map is not.** It is published to no host (a snapshot that lends it is not written), declared without
   `sce:direction`; it is taken whole into or out of no other map; it is walked only where it stands, each value lent
   where its stripe holds it, so a body that writes it or takes the machine whole is refused; and a document that
   holds one and calls an algorithm that takes or returns a map is refused, since no lent map of open count is
   handed to an algorithm yet (D5 item 5). Each is refused by name.
3. **The lifetime is the runs'.** The policy carries `'sce_open` only where it holds a map in stripes; a machine
   whose open values bound nothing it holds takes the values and no run.
4. **A put answers the width through the statement.** A put of a value past the open width is the runtime's
   `CapacityExceeded`, returned through the statement's closure, so `error.execution` is raised, the block ends and
   the map is as it was (D5 item 1); a put into a full map answers as one into any map does (item 2).
5. **The map's bound in its type** is its count's build maximum, held to `u32::MAX - 2`, what the runtime's map
   numbers; the open's `Short` refusal names a run lent shorter than the open count needs.
6. **A restore past the open** is `StateRefusal` with `is_past_open()`, a refusal of the one type a restore already
   answers, rather than a variant of its own.
7. **A test component** that declares an open value is refused on every target where the statechart is lowered:
   the profile's runtime starts it with no value and lends it no run (D1).
8. **The conformance fixtures** of S11 15's and S11 35's shapes are not written in this step: the fixture above is
   S11 15's shape at two opens, replayed by the lanes that open it, and S11 35's waits for its list.
9. **A function handed the event's data names its type.** The projection `Self::EventData<'e>` holds only where the
   policy outlives `'e`, which a policy that borrows proves nowhere a runtime hook (`execute_entry_actions` and the
   others) is written: the hook states no such bound, and an implementation may not add one its trait does not
   state. So each hook a generated machine writes, and each function of its own that runs a guard or content, takes
   the type the policy's `EventData` is, `<Machine>EventData<'_>` or `()`, which the compiler holds to the trait's
   projection, and the policy's `type EventData<'e>` states the trait's `where Self: 'e` again. Every machine is
   written so, whether its policy borrows or not.
