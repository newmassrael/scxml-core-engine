# ADR 0262 — A C++ machine holds its runtime's texts in the storage its deployment names, and one body reads and validates for both

- Status: Proposed (2027-01-02). Nothing is built. The questions at the end are the owner's.
- Requested by: the owner, 2027-01-02: the C++ runtime and the generated code in two configurations, with dynamic
  allocation and without it, as one body of reading and validation logic in which only the storage types differ.
- Amends, once accepted and landed (each amended record gains an "Amended by: ADR 0262" line in the landing that
  moves it):
  - ADR 0236 D1, the row "dynamic allocation": "Nothing is allocated once a machine is built" is said of a machine
    whose storage is fixed (D1 here). A machine whose storage is grown is held to every other row and not to this
    one. D6 item 4 counts the fixed machines alone, and gains the cases of D7.
  - ADR 0086 section 16.12: item 1's storage parameter reaches the runtime's own types and not a document's values
    alone; item 2 gains the machine's key beside the variable's and the event's; item 7's reader step and the
    engine's queue are steps of D8.
- Related: ADR 0086 sections 7.4 and 16 (one bounded type, every collection bounded, the storage a deployment's),
  ADR 0110 (C11's freestanding core: a seam or a separate unit, never a preprocessor switch), ADR 0134 (a text
  written into a buffer its bounds size), ADR 0053 (a feature only adds), ADR 0076 and ADR 0132 (queue depths proven
  from a document), ADR 0087 (a refusal as data), ADR 0256 (the generated header's held texts).

## Context

ADR 0236 D1 holds generated C++ and what it includes to allocating nothing once a machine is built, and ADR 0086
section 16.12 holds a document's values in place, by a storage parameter (`Inline` or `Heap`,
`sce/forge/bounded.h`). The runtime around those values has no such parameter: a refusal's sentence and pointer, a
delivered event's name, data and origin, the stacks a reader walks with and the text a value is written as are
`std::string` and `std::vector` for every machine.

A static analyser run over two generated machines and every header they include, at commit 2f79e9e12e, reports 236
findings of dynamic allocation in 35 files. Classified by what the allocation holds (each finding's source line read
and placed by hand, by file and line):

| What it holds | Findings | Files |
|---|---|---|
| The delivered event's envelope: name, data, type, send id, invoke id, origin, sender, route | 79 | `EventMetadata.h`, `EventOrigin.h`, `SendHelper.h`, `SendSchedulingHelper.h`, `IOProcessorHelper.h`, `StaticExecutionEngine.h`, `ErrorData.h` and others |
| A refusal: sentence, path, strict pointer | 37 | `EventPayloadLift.h`, `IRegexp.h`, `Latin1Bytes.h`, `SessionId.h` |
| A value written as JSON or as text | 35 | `JsonText.h`, `EventPayloadLift.h`, `ScriptValueJson.h`, `ValueText.h`, `SessionId.h` |
| A host service's record: host invocations, host processors, seam breach, trace | 27 | `HostInvokeLedger.h`, `HostProcessor.h`, `TracePort.h` |
| A diagnostic or an exception's text | 16 | `LogFormat.h`, `LogSink.h`, `ScriptSessionFailure.h`, `EventDescriptor.h` and others |
| A walk's working state: open containers, names seen, element positions, event tokens | 15 | `EventPayloadLift.h`, `IRegexp.h`, `EventMatchingHelper.h` |
| A temporary a value is decoded into before it is moved into its place | 12 | `EventPayloadLift.h`, `Latin1Bytes.h`, `IRegexp.h`, `algorithm.h` |
| An object that lives as long as its machine (`make_shared`, `make_unique`) | 8 | `StaticExecutionEngine.h`, `EngineInbox.h`, `TreeSessions.h`, a machine's deployment reader |
| A script value | 7 | `SCXMLTypes.h` |

`EventPayloadLift.h` is the largest file, with 54. About half of the 236 (120) construct an empty container or a
string from a literal, which may allocate nothing at run time (ADR 0256): the analyser counts the type, not the
call. It does not count growth (`push_back`, the engine's `std::deque`, `std::map`, `std::any` and
`std::function`), so the list is not the list of places that allocate. The count of D6 item 4 is what says that.

The other runtimes:

- **C11** is freestanding with no heap (ADR 0110), and reads a payload where it lies. A refusal is a static sentence
  with no sender's text in it, of at most 120 bytes, asserted at compile time (`SCE_PAYLOAD_REFUSAL_MAX_LEN`);
  the pointer is written into the caller's buffer and is never cut within a token; a repeated name is found by
  comparing members where they lie, with nothing kept. An origin past its bound is refused whole, and an id is cut
  (`sce_copy_bounded_id`).
- **Rust** names `Inline` and `Heap` for values. Its bare-metal profile has no typed payload lift at all, and its
  engine's event strings are `heapless::String<256>` there, where `sce_string_from_str` answers the empty string
  for a longer one (`backends/rust/runtime/src/lib.rs`). This ADR copies the names and not that answer.

## Decision

### D1. The two configurations are the two storages that exist, and there is no second body

A machine's storage is **fixed** or **grown**, the words ADR 0086 section 16.1 has, and in C++ they are the marker
types `SCE::Forge::Inline` and `SCE::Forge::Heap`. Every runtime type whose size varies becomes a template over the
marker and takes its text and list types from it (`S::template Text<N>`, `S::template List<T, N>`). The functions
that read, validate, walk and write are templates over those types or over a view, so each rule is written once.
`Heap` ignores the number; `Inline` reserves it.

The marker has no default. A generated policy names it (`using Storage = ...`), and the engine reads the policy's. A
type a host names without a policy takes the marker as an argument.

There is no macro, no CMake option and no second header. A switch of the preprocessor would make two programs in one
build's text, and one program two units could read differently (ADR 0110, D2; ADR 0236, Alternatives). A template
argument is part of the type, so two machines of one program may differ, and a mixed use is a type error or a
checked conversion.

### D2. A deployment selects, by the key it already has one level up

`machines.<m>.storage: fixed | grown` is the storage of the runtime types of that machine and of every value the
deployment does not name. `variables.<v>.storage` and `events.<e>.storage` (16.12, item 2) override it for their
value, both ways. The generator reads the key and writes the marker; a deployment that writes it for a lane that does
not read it is refused by name.

With no key, a machine is fixed, as its values are today (16.12, item 2), unless it runs a script engine, whose
values no type bounds (ADR 0086 section 8, item 1): that machine is grown, and a deployment naming it `fixed` is
refused by name (`codegen/script-engine-storage-fixed`, with its row in docs/SCE_ACCEPTED_SUBSET.md).

### D3. What the fixed configuration covers

| Part | Fixed configuration |
|---|---|
| The generated machine, the policy, every algorithm and codec call it makes | yes |
| The runtime headers it includes (the closure of ADR 0236 D2): payload lift, writers, engine, queues, scheduler, doors | yes |
| The C11 runtime headers C++ reads (ADR 0236 D2) | already allocation-free |
| A codec's own record (16.12, item 7: grown form, bounded by its field) | no; unchanged (question 5) |
| The saved unit (`<stem>_sm_saved.h`, `saved/`) | no: saving and restoring stand beside a run and are not counted (ADR 0236 D6) |
| `sce/test/`, the test headers, the trace port | no: a test's and a tool's |
| Script engines and `scripting/` | no (D2) |
| The Interpreter | out of this ADR |

A codec is generated with no machine whose deployment could name it, and stays as 16.12 item 7 says.

### D4. Bounds: the document's where it has one, the deployment's for what the outside sends

A `string`, `bytes`, list, map or set with no bound is no type of the language (ADR 0086 sections 1.4 and 16.1), so
no configuration meets an unbounded value of a document: it is refused by `validation` for both, today. What a
document does not bound is what arrives from outside it. Each has one source of its bound:

| Text | Bound from |
|---|---|
| A field of a schema, a variable, a payload | the document's type |
| What the machine's own `<send>` writes, a computed event name or target | the text bound analysis the generator runs (ADR 0134 D2) and the event's `DATA_MAX_LEN` (ADR 0086 section 8) |
| The data of a delivery whose event has no schema | the deployment; default 255 bytes, C11's `SCE_UNTYPED_EVENT_DATA_MAX_LEN` |
| An event name, send id, invoke id, origin address and type, session id | the deployment; defaults C11's `SCE_MAX_ID_LEN` 64, `SCE_MAX_URI_LEN` 256, `SCE_MAX_SESSION_ID_LEN` 128 |
| Queue depths | what the document proves (ADR 0076, ADR 0132), else the deployment (the inbox, ADR 0086 section 16.7) |
| A refusal's path and pointer | the document's schema; a delivery refused for its nesting keeps the 256 bytes it has (`DELIVERY_PATH_BOUND`) |
| A refusal's sentence | computed from the document (D5) |
| Nesting depth of a text | `JsonText::MAX_DEPTH`, 64, as now |

The generator writes each number as a constant of the policy, so the runtime holds none of its own.

### D5. What the fixed configuration does at a bound: data is refused, a diagnostic is shortened

1. **Data is never shortened.** An event name, data, id or origin past its bound is refused whole at the door that
   takes it, counted, and raised as the platform's error where a machine is there to raise it to, as a text past its
   declared bound is (ADR 0086 section 16.1, item 3). The door answers a `[[nodiscard]]` result in both
   configurations, and a grown one never refuses on an envelope's length. A `<send>` whose written data passes the bound is not
   sent and raises `error.execution`.
2. **A strict pointer is a prefix of whole tokens.** It is cut between tokens and never within one, so it names an
   ancestor of the place and is still a pointer (what `scanTooDeep` and `sce_payload_pointer_join` do).
3. **A sentence is never refused and is cut only in what a sender wrote.** Its capacity is the longest sentence the
   document can make: the literals, the longest path, the alias names and the digits of a bound. Two sentences quote
   a sender's text (the repeated name, the unknown variant); that fragment is cut at a UTF-8 character boundary to 64
   bytes and marked `...`. The code, the pointer and the bound, which are what a statechart reads as data (ADR 0087),
   are the same in both configurations.
4. **A walk keeps nothing it would have to grow.** The path of a value is not built as it is read: a value holds its
   segment and its parent on the walk's own stack, and the path and pointer are rendered when a refusal is made.
   Element positions are visited as they are found, not listed first. A repeated name is found by comparing members
   where they lie, as C11 does; today's grown reader searches a vector for each name, so the order of work is the
   same. The open containers are at most `MAX_DEPTH`.
5. **A value is judged and then written where it stands.** No temporary string or byte vector is decoded first
   (16.12 already says so of the place; the temporaries go).
6. **Writing JSON and text goes to a sink**, as `sce-json-text` does on Rust: one writer, over an inline or a growing
   sink, and an inline sink that overflows refuses (item 1).

These walks are the ones both configurations use: one body.

### D6. One API

`reason()`, `pointer()` and `path()` answer `std::string_view`, and so do the accessors of an event's name, data, ids
and origin, whatever the storage. A host reads one API, and switching a deployment changes no host source that reads.
`bound()` and `code()` are as they are. A value a host builds and hands in takes a view.

This breaks source once: a host that writes `return refusal.reason();` from a function returning `std::string`, or
`"..." + refusal.reason()`, writes `std::string(...)`. Three test hosts and `sce/test/` do today. The landing carries
a `docs/migration/` entry. The types a host receives that own storage (`HostInvokeRequest` and its kin) name the
machine's marker through the alias the machine publishes, so a host of one configuration writes no marker.

### D7. The gate counts, and both configurations are compared

- D6 item 4 of ADR 0236 counts `operator new` inside the calls a scenario makes into a built machine. Every corpus
  machine is generated fixed and must count zero; the baseline's allocation lines go to nothing as D8 lands.
- Every case of `tests/json_text/payload_refusal.json` and a case at each bound of D4 (filled, and one past it) run
  against both storages under the counting operator: zero for fixed, and the same code, pointer and bound from both.
  A sentence is compared where nothing was cut. A scenario of the corpus replayed grown answers as it does fixed.
- A deployment test: the key, its override by a variable's and an event's, and the refusal of `fixed` for a script
  machine.
- The count does not see `malloc` called by the C library nor the ABI's allocation of a thrown exception. A throw is a
  host's programming error here and is not changed by this ADR; the C library routines are already outside the rule
  set (ADR 0236 D1), and question 6 asks whether the count should see `malloc` too.

### D8. Order of work

Each step lands alone, keeps behaviour, has a test that fails without it, and shrinks the gate's baseline.

1. `EventPayloadLift.h`, the walks: `checkText`, element positions, the lift scan and the member-name reading keep
   nothing (D5 item 4). No API change, and one program for both configurations. The smallest step.
2. The same header, the readers: judge then write in place, no temporaries (D5 item 5), and read a text by pointer
   and length, so a `<sce:lift>` copies nothing (16.12, item 7).
3. The same header, the refusal and the value's path: the storage parameter, the views (D6), the computed capacity,
   the migration entry. With it, `IRegexp.h`, `Latin1Bytes.h` and `SessionId.h`.
4. The writers: `JsonText.h`, `ValueText.h`, `ScriptValueJson.h` and the payload's own, over a sink.
5. The machine key (D2) and the policy's constants, with the door's refusal result (D5 item 1), for the envelope:
   `EventMetadata`, origin, the send helpers, `ErrorData`.
6. The engine: its queues, the scheduler, the type-erased payload and the objects it makes (step 7 of ADR 0236's order of
   work for its header).
7. The host services: invocation ledger, host processors, seam breach.

## Consequences

- One deployment key decides whether a machine allocates once built, and the analyser's findings for a fixed machine
  are owed by the runtime alone, step by step. A grown machine is allowed to allocate.
- A fixed machine is larger by its bounds. The stack budget of ADR 0086 section 16.12 (item 4) counts the values and
  must count the runtime's texts as these steps land.
- A fixed machine answers differently from a grown one in one place: a delivery past an envelope bound is refused.
- An analyser that reads a template body it never instantiates may still flag the grown types. Not measured.

## Alternatives considered

- **Two header sets, or a macro around the allocating lines.** Two programs, one of which a build does not read, and
  the duplication the owner asked against (ADR 0110, D2).
- **A separate freestanding C++ runtime over the C11 one.** A second body of reading and validation, which the other
  runtimes already show drifts apart (ADR 0087, the shared refusal table).
- **Custom allocators over `std::string` and `std::vector`.** An arena is still dynamic allocation to the analyser and
  to the count, and its size is a number nobody derived from a document.
- **`std::pmr`.** The toolchains of ADR 0233 include GCC 8.3, whose library support for it was not checked; and it
  keeps the types the analyser counts.
- **Refusing a refusal whose sentence does not fit.** The delivery is already refused; there is nothing else to
  answer.

## Open questions for the owner

1. **The default.** D2 makes a machine with no key fixed (a script machine grown). The other choice is grown unless a
   deployment asks for fixed, which changes nothing for a host that does not ask and drops ADR 0236's guarantee by
   default. Recommended: fixed.
2. **Envelope bounds and their keys.** C11's numbers as defaults (D4). The keys under `machines.<m>` are not designed
   here.
3. **A sender's fragment in a sentence.** Cut to 64 bytes with a mark (D5 item 3), or no fragment in either
   configuration, as C11 says it.
4. **Allocation while a machine is built.** ADR 0236 permits it and D3 leaves it so. Recommended: a fixed machine
   holds its clock, sessions, invokers, inbox and deployment in place and allocates nothing at all, once step 6 lands
   and the count includes construction. A host could then place a machine in static memory.
5. **Codec records** stay grown (16.12, item 7), so a machine that holds one is not allocation-free through it.
   Either a deployment can name a codec's storage, which needs a place to say it, or this stays.
6. **Counting `malloc`** beside `operator new` in the gate.
